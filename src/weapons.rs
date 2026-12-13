use crate::settings::Action;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub(super) enum Tool {
    Tongue = 0,
    Resonator = 1,
    Riveter = 2,
    Repeater = 3,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ammo {
    None,
    Cells,
    Rivets,
}

pub(super) struct Weapon {
    pub name: &'static str,
    pub ammo: Ammo,
    pub binding: Action,
}

impl Tool {
    pub const ALL: [Self; 4] = [Self::Tongue, Self::Resonator, Self::Riveter, Self::Repeater];

    pub const fn definition(self) -> Weapon {
        match self {
            Self::Tongue => Weapon { name: "TONGUE", ammo: Ammo::None, binding: Action::Tongue },
            Self::Resonator => Weapon { name: "RESONATOR", ammo: Ammo::Cells, binding: Action::Resonator },
            Self::Riveter => Weapon { name: "RIVETER", ammo: Ammo::Rivets, binding: Action::Riveter },
            Self::Repeater => Weapon { name: "REPEATER", ammo: Ammo::Cells, binding: Action::Repeater },
        }
    }

    pub const fn save_id(self) -> u8 {
        self as u8
    }

    pub fn from_save_id(id: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|tool| tool.save_id() == id)
    }

    pub const fn bindings() -> [Action; Self::ALL.len()] {
        let mut actions = [Action::Tongue; Self::ALL.len()];
        let mut index = 0;
        while index < Self::ALL.len() {
            actions[index] = Self::ALL[index].definition().binding;
            index += 1;
        }
        actions
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct PlayerLoadout {
    pub hp: u8,
    pub armor: u8,
    pub ammo: u16,
    pub backpack: bool,
    pub repair_plate: bool,
    pub guided_riveter: bool,
    pub focused_resonator: bool,
    pub tuned_repeater: bool,
    pub rivets: u8,
    pub tool: Tool,
    owned: [bool; Tool::ALL.len()],
}

impl PlayerLoadout {
    pub const MAX_SAVED_CELLS: u16 = 999;

    pub fn cells_capacity(&self) -> u16 {
        if self.backpack {
            400
        } else {
            200
        }
    }
    pub fn rivets_capacity(&self) -> u8 {
        if self.backpack {
            100
        } else {
            50
        }
    }

    pub fn add_rivets(&mut self, amount: u8) {
        let cap = self.rivets_capacity();
        if self.rivets < cap {
            self.rivets = self.rivets.saturating_add(amount).min(cap);
        }
    }

    pub fn absorb_hit(&mut self, damage: u8) {
        let before = self.armor;
        crate::combat::absorb_damage(&mut self.hp, &mut self.armor, damage);
        if self.repair_plate && self.hp > 0 && self.armor < before && self.armor <= 20 {
            self.armor += 20;
            self.repair_plate = false;
        }
    }

    pub fn add_cells(&mut self, amount: u16) {
        let cap = self.cells_capacity();
        if self.ammo < cap {
            self.ammo = self.ammo.saturating_add(amount).min(cap);
        }
    }

    pub fn new() -> Self {
        let mut loadout = Self {
            hp: crate::combat::PLAYER_HP,
            armor: 0,
            ammo: 0,
            backpack: false,
            repair_plate: false,
            guided_riveter: false,
            focused_resonator: false,
            tuned_repeater: false,
            rivets: 0,
            tool: Tool::Tongue,
            owned: [false; Tool::ALL.len()],
        };
        loadout.grant(Tool::Tongue);
        loadout
    }

    pub fn owns(&self, tool: Tool) -> bool {
        self.owned[tool as usize]
    }

    pub fn owned_tools(&self) -> impl Iterator<Item = Tool> + '_ {
        Tool::ALL.into_iter().filter(|&tool| self.owns(tool))
    }

    pub fn grant(&mut self, tool: Tool) -> bool {
        !std::mem::replace(&mut self.owned[tool as usize], true)
    }

    pub fn has_ammo(&self, tool: Tool) -> bool {
        match tool.definition().ammo {
            Ammo::None => true,
            Ammo::Cells => self.ammo > 0,
            Ammo::Rivets => self.rivets > 0,
        }
    }
}
