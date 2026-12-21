interface Named {
    val label: String
    fun greet(): String = "hello from $label"
}

interface Priced {
    val price: Int
    fun discounted(percent: Int): Int = price - price * percent / 100
}

abstract class Product(override val label: String, protected val base: Int) : Named, Priced {
    abstract fun category(): String

    override val price: Int
        get() = base

    open fun describe(): String = "${category()}:$label@$price"

    override fun greet(): String = "product ${super.greet()}"
}

open class Book(title: String, base: Int, val pages: Int) : Product(title, base) {
    override fun category(): String = "book"

    override fun describe(): String = super.describe() + " (${pages}p)"
}

class Ebook(title: String, base: Int) : Book(title, base, 0) {
    override fun category(): String = "ebook"

    override val price: Int
        get() = super.price / 2

    override fun discounted(percent: Int): Int = super.discounted(percent + 10)
}

class Gadget(name: String, base: Int) : Product(name, base) {
    override fun category(): String = "gadget"
}

class Warehouse(private val products: List<Product>) {
    fun total(): Int = products.sumOf { it.price }

    fun labels(): String = products.joinToString(separator = " | ") { it.label }

    fun cheapest(): Product? = products.minByOrNull { it.price }
}

interface Visitor<R> {
    fun visitBook(b: Book): R
    fun visitOther(p: Product): R
}

fun <R> Product.accept(v: Visitor<R>): R = when (this) {
    is Book -> v.visitBook(this)
    else -> v.visitOther(this)
}

fun main() {
    val items: List<Product> = listOf(
        Book("Dune", 20, 612),
        Ebook("Neuromancer", 12),
        Gadget("Lamp", 35),
        Book("Emma", 8, 474)
    )
    for (p in items) {
        println(p.describe())
        println(p.greet())
        println("discounted=${p.discounted(20)}")
    }
    val w = Warehouse(items)
    println("total=${w.total()}")
    println(w.labels())
    println("cheapest=${w.cheapest()?.label}")
    val counter = object : Visitor<Int> {
        var books = 0
        override fun visitBook(b: Book): Int {
            books++
            return b.pages
        }

        override fun visitOther(p: Product): Int = 0
    }
    val pages = items.sumOf { it.accept(counter) }
    println("pages=$pages books=${counter.books}")
    val named: Named = items[2]
    println(named.label + " " + (named is Priced))
}
