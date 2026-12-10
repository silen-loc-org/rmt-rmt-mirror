// Shopping cart: an abstract class with a secondary constructor, init order, and a lateinit collaborator.
abstract class Discount(val code: String) {
    abstract fun apply(total: Int): Int

    override fun toString(): String = "Discount($code)"
}

class Percent(code: String, private val pct: Int) : Discount(code) {
    override fun apply(total: Int): Int = total - total * pct / 100
}

class Flat(code: String, private val amount: Int) : Discount(code) {
    init {
        println("flat discount $code of $amount")
    }

    override fun apply(total: Int): Int = maxOf(0, total - amount)
}

interface Priced {
    val unitPrice: Int
    val label: String
        get() = "item@$unitPrice"
}

class Item() : Priced {
    override var unitPrice: Int = 0
    override var label: String = "default"

    constructor(name: String, price: Int) : this() {
        label = name
        unitPrice = price
        println("created $name")
    }

    constructor(price: Int) : this("bare", price)
}

class Cart {
    private val lines = mutableListOf<Pair<Item, Int>>()
    lateinit var discount: Discount
    private var checks = 0

    init {
        println("cart opened")
    }

    fun add(item: Item, qty: Int = 1): Cart {
        require(qty > 0) { "qty must be positive: $qty" }
        lines.add(item to qty)
        return this
    }

    fun subtotal(): Int = lines.sumOf { (item, qty) -> item.unitPrice * qty }

    fun total(): Int {
        checks++
        return if (::discount.isInitialized) discount.apply(subtotal()) else subtotal()
    }

    fun checks(): Int = checks
}

fun main() {
    val cart = Cart()
    val pen = Item("pen", 3)
    val book = Item(12)
    cart.add(pen, 4).add(book)
    println("subtotal=${cart.subtotal()}")
    println("total(no discount)=${cart.total()}")

    cart.discount = Percent("TEN", 10)
    println("total(10%)=${cart.total()}")
    cart.discount = Flat("FIVE", 5)
    println("total(flat)=${cart.total()}")
    println("discount=${cart.discount}")

    val r = runCatching { cart.add(pen, 0) }
    println(r.exceptionOrNull()?.message)
    println("checks=${cart.checks()}")

    println(pen.label + " " + book.label)
    println(book.unitPrice + pen.unitPrice)
    val items = listOf(pen, book).map { it.label }
    println(items)

    val fresh = Cart()
    println(runCatching { fresh.discount }.isFailure)
    println("fresh total=${fresh.total()}")

    val discounts: List<Discount> = listOf(Percent("A", 50), Flat("B", 100), Percent("C", 0))
    for (d in discounts) println("${d.code}: ${d.apply(80)}")
    println(discounts.minByOrNull { it.apply(200) })
}
