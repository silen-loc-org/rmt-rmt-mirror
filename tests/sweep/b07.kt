// Class hierarchy: abstract members, interface default methods calling each other, super calls.
interface Priced {
    fun base(): Int
    fun taxed(): Int = base() + tax()
    fun tax(): Int = base() / 10
}

abstract class Product(val sku: String) : Priced {
    abstract fun category(): String

    open fun label(): String = "${category()}/$sku"

    override fun base(): Int = 100
}

class Book(sku: String, private val pages: Int) : Product(sku) {
    override fun category(): String = "book"

    override fun base(): Int = super.base() + pages / 10

    override fun label(): String = "[${super.label()}] pages=$pages"
}

class Gadget(sku: String, private val watts: Int) : Product(sku) {
    override fun category(): String = "gadget"

    override fun tax(): Int = super.tax() + (if (watts > 50) 5 else 0)
}

class Gift(sku: String, private val inner: Product) : Product(sku) {
    override fun category(): String = "gift"

    override fun base(): Int = inner.taxed() + 2

    override fun label(): String = "gift(${inner.label()})"
}

interface Greeter {
    fun name(): String
    fun greet(): String = "hello ${name()}"
    fun shout(): String = greet().uppercase()
}

open class Person(private val first: String) : Greeter {
    override fun name(): String = first
}

class Teacher(first: String, private val subject: String) : Person(first) {
    override fun name(): String = "Prof. ${super.name()}"

    override fun greet(): String = "${super.greet()} from $subject"
}

fun describe(p: Priced): String = when (p) {
    is Book -> "book:${p.taxed()}"
    is Gift -> "gift:${p.taxed()}"
    is Product -> "product:${p.taxed()}"
    else -> "priced:${p.taxed()}"
}

fun main() {
    val products: List<Product> = listOf(
        Book("B-1", 250),
        Gadget("G-7", 60),
        Gadget("G-8", 20)
    )
    for (p in products) {
        println("${p.label()} base=${p.base()} tax=${p.tax()} total=${p.taxed()}")
    }
    val gift = Gift("X-1", products[0])
    println(gift.label())
    println(describe(gift))
    println(describe(products[1]))
    println(describe(object : Priced {
        override fun base(): Int = 7
    }))

    val t = Teacher("ada", "math")
    println(t.greet())
    println(t.shout())
    val plain: Greeter = object : Person("bob") {}
    println(plain.greet())
    println(plain.shout())

    val sum = products.sumOf { it.taxed() }
    println("sum=$sum")
    val categories = products.map { it.category() }.distinct()
    println(categories)
    val heavy = products.filterIsInstance<Gadget>().count { it.tax() > 5 }
}
