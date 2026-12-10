// A vending machine: an enum with a constructor and per-entry bodies, a when over it with exhaustive
// branches, a mutable stock Map, custom exceptions, a state variable and a coin-change routine.
enum class Coin(val cents: Int) {
    NICKEL(5), DIME(10), QUARTER(25), DOLLAR(100);

    fun isLarge(): Boolean = when (this) {
        QUARTER, DOLLAR -> true
        else -> false
    }
}

enum class Slot(val price: Int) {
    A1(35) {
        override fun label(): String = "chips"
    },
    B2(75) {
        override fun label(): String = "soda"
    },
    C3(120);

    open fun label(): String = "item@${name.lowercase()}"
}

class SoldOut(val slot: Slot) : Exception("sold out: ${slot.name}")

class Machine(stock: Map<Slot, Int>) {
    private val stock = stock.toMutableMap()
    private var credit = 0
    val sales = mutableListOf<String>()

    fun insert(vararg coins: Coin): Int {
        for (c in coins) credit += c.cents
        return credit
    }

    fun select(slot: Slot): String {
        val left = stock[slot] ?: 0
        if (left == 0) throw SoldOut(slot)
        if (credit < slot.price) return "need ${slot.price - credit} more"
        stock[slot] = left - 1
        val change = credit - slot.price
        credit = 0
        sales.add(slot.label())
        return "vended ${slot.label()} change=${makeChange(change)}"
    }

    private fun makeChange(amount: Int): List<Coin> {
        var rest = amount
        val out = mutableListOf<Coin>()
        for (c in Coin.entries.sortedByDescending { it.cents }) {
            while (rest >= c.cents) {
                out.add(c)
                rest -= c.cents
            }
        }
        check(rest == 0) { "cannot make change for $amount" }
        return out
    }

    fun stockLeft(): Map<Slot, Int> = stock.toSortedMap()
}

fun main() {
    val m = Machine(mapOf(Slot.A1 to 2, Slot.B2 to 1, Slot.C3 to 0))
    println(m.insert(Coin.QUARTER, Coin.QUARTER))
    println(m.select(Slot.A1))
    println(m.insert(Coin.DOLLAR))
    println(m.select(Slot.B2))
    println(m.select(Slot.A1))
    try {
        m.select(Slot.C3)
    } catch (e: SoldOut) {
        println(e.message)
    }
    println(m.insert(Coin.DIME, Coin.NICKEL))
    println(m.select(Slot.A1))
    println(m.stockLeft())
    println(m.sales)
    println(Coin.entries.filter { it.isLarge() })
    println(Slot.entries.map { "${it.name}:${it.label()}:${it.price}" })
    println(Coin.DIME.compareTo(Coin.QUARTER))
    val total = Coin.entries.sumOf { it.cents }
    println("all coins sum to $total")
    println(Slot.valueOf("B2").ordinal)
}
