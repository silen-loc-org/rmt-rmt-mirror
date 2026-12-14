// Members of intersection bounds: a property or a function of the second bound, of the first, of a third bound, through a
// lambda, a loop, a safe call, and a class bound that comes second in the source.
interface Named {
    val name: String
    fun tag(): String
}

interface Priced {
    val price: Int
    fun cost(n: Int): Int
}

interface Sized {
    val size: Int
    fun grow(by: Int): Int
}

open class Base(val base: Int) {
    open fun fbase(): Int = base
}

data class Gadget(override val name: String, override val price: Int, override val size: Int) : Named, Priced, Sized {
    override fun tag(): String = "g"
    override fun cost(n: Int): Int = price * n
    override fun grow(by: Int): Int = size + by
}

class Widget(val w: Int) : Base(w), Named, Priced {
    override val name: String = "w$w"
    override val price: Int = w * 10
    override fun tag(): String = "w"
    override fun cost(n: Int): Int = price + n
}

fun <T> pricey(xs: List<T>): T? where T : Named, T : Priced = xs.maxByOrNull { it.price }

fun <T> priceOf(x: T): Int where T : Named, T : Priced = x.price

fun <T> costOf(x: T): Int where T : Named, T : Priced = x.cost(3)

fun <T> nameAndTag(x: T): String where T : Named, T : Priced = x.name + x.tag()

fun <T> three(x: T): Int where T : Named, T : Priced, T : Sized = x.price + x.size + x.grow(2) + x.cost(1)

fun <T> sumPrices(xs: Iterable<T>): Int where T : Named, T : Priced {
    var total = 0
    for (x in xs) total += x.price
    return total
}

fun <T> namesOf(xs: List<T>): List<String> where T : Named, T : Priced = xs.map { it.name }

fun <T> safePrice(x: T?): Int where T : Named, T : Priced = x?.price ?: -1

fun <T> classSecond(x: T): Int where T : Priced, T : Base = x.base + x.fbase() + x.price

fun <T> classSecondCall(x: T): Int where T : Priced, T : Base = x.cost(2) + x.fbase()

fun <T> repeated(x: T): Int where T : Named, T : Priced = x.price + x.price * 2

fun takePriced(p: Priced): Int = p.price

fun <T> passed(x: T): Int where T : Named, T : Priced = takePriced(x)

fun <T> viaLocal(x: T): Int where T : Named, T : Priced {
    val y = x
    return y.price
}

fun main() {
    val gadgets = listOf(Gadget("pen", 3, 1), Gadget("desk", 120, 9), Gadget("cup", 5, 0))
    println(pricey(gadgets)?.name)
    println(priceOf(gadgets[0]))
    println(costOf(gadgets[1]))
    println(nameAndTag(gadgets[2]))
    println(three(gadgets[1]))
    println(sumPrices(gadgets))
    println(namesOf(gadgets))
    println(safePrice<Gadget>(null))
    println(safePrice(gadgets[0]))
    println(classSecond(Widget(4)))
    println(classSecondCall(Widget(4)))
    println(repeated(gadgets[0]))
    println(passed(gadgets[2]))
    println(viaLocal(gadgets[1]))
    println(pricey(listOf<Widget>(Widget(2), Widget(7)))?.name)
}
