#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemType {
    Sword,
    Axe,
    Potion,
    ArmorRanger,
    ArmorPeasant,
}

impl ItemType {
    pub fn name(self) -> &'static str {
        match self {
            ItemType::Sword => "Espada de Ferro",
            ItemType::Axe => "Machado de Guerra",
            ItemType::Potion => "Pocao de Vida",
            ItemType::ArmorRanger => "Armadura Ranger",
            ItemType::ArmorPeasant => "Armadura Campones",
        }
    }

    pub fn short_label(self) -> &'static str {
        match self {
            ItemType::Sword => "Espada",
            ItemType::Axe => "Machado",
            ItemType::Potion => "Pocao",
            ItemType::ArmorRanger => "Ranger",
            ItemType::ArmorPeasant => "Campones",
        }
    }

    pub fn color(self) -> [f32; 4] {
        match self {
            ItemType::Sword => [0.75, 0.80, 0.88, 1.0],
            ItemType::Axe => [0.65, 0.35, 0.25, 1.0],
            ItemType::Potion => [0.88, 0.22, 0.30, 1.0],
            ItemType::ArmorRanger => [0.20, 0.62, 0.32, 1.0],
            ItemType::ArmorPeasant => [0.58, 0.44, 0.28, 1.0],
        }
    }

    pub fn attack_bonus(self) -> f32 {
        match self {
            ItemType::Sword => 12.0,
            ItemType::Axe => 18.0,
            _ => 0.0,
        }
    }

    pub fn defense_bonus(self) -> f32 {
        match self {
            ItemType::ArmorRanger => 10.0,
            ItemType::ArmorPeasant => 5.0,
            _ => 0.0,
        }
    }

    pub fn is_weapon(self) -> bool {
        matches!(self, ItemType::Sword | ItemType::Axe)
    }

    pub fn is_armor(self) -> bool {
        matches!(self, ItemType::ArmorRanger | ItemType::ArmorPeasant)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct InventorySlot {
    pub item_type: Option<ItemType>,
    pub quantity: u32,
}

impl InventorySlot {
    pub const fn empty() -> Self {
        Self {
            item_type: None,
            quantity: 0,
        }
    }
}

pub const INVENTORY_SLOTS: usize = 16;

pub struct Inventory {
    pub slots: [InventorySlot; INVENTORY_SLOTS],
    pub selected: Option<usize>,
    pub equipped_weapon: Option<ItemType>,
    pub equipped_armor: Option<ItemType>,
}

impl Inventory {
    pub fn new() -> Self {
        Self {
            slots: [InventorySlot::empty(); INVENTORY_SLOTS],
            selected: None,
            equipped_weapon: None,
            equipped_armor: None,
        }
    }

    pub fn add_item(&mut self, item: ItemType) -> bool {
        // Empilha apenas poções
        if item == ItemType::Potion {
            for slot in &mut self.slots {
                if slot.item_type == Some(ItemType::Potion) {
                    slot.quantity += 1;
                    return true;
                }
            }
        }
        for slot in &mut self.slots {
            if slot.item_type.is_none() {
                slot.item_type = Some(item);
                slot.quantity = 1;
                return true;
            }
        }
        false
    }

    pub fn move_or_swap(&mut self, from: usize, to: usize) {
        if from < INVENTORY_SLOTS && to < INVENTORY_SLOTS && from != to {
            self.slots.swap(from, to);
        }
    }

    pub fn take_one(&mut self, idx: usize) -> Option<ItemType> {
        if idx >= INVENTORY_SLOTS {
            return None;
        }
        let item = self.slots[idx].item_type?;
        if self.slots[idx].quantity > 1 {
            self.slots[idx].quantity -= 1;
        } else {
            self.slots[idx] = InventorySlot::empty();
            if self.selected == Some(idx) {
                self.selected = None;
            }
        }
        Some(item)
    }
}
