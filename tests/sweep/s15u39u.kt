
fun <T> maxBy2(a: T, b: T, order: Comparator<in T>): T where T : Any =
    if (order.compare(a, b) >= 0) a else b
fun <T> firstOf(xs: List<out T>): T = xs[0]
fun addNums(xs: MutableList<in Number>) { xs.add(1) }
fun lenSum(arr: Array<out String>): Int = arr.size
fun <T> mutOut(xs: MutableList<out T>): Int = xs.size
fun <T : Any> cmpIn(c: Comparable<in T>, t: T): Int = c.compareTo(t)
fun starList(xs: List<*>): Int = xs.size
fun starMap(m: MutableMap<String, *>): Int = m.size
fun <T> nested(m: Map<String, MutableList<in T>>): Int = m.size
fun retWild(): List<out String> = listOf("a")
fun retOutDecl(): Comparator<in String> = Comparator.naturalOrder()
fun finalArg(xs: List<String>): Int = xs.size
fun finalOutArg(xs: List<out String>): Int = xs.size
fun <T> nestedIn(m: Map<String, MutableList<in T>>): Int = m.size
class Holder<T>(val cmp: Comparator<in T>, val items: List<out T>)
class Box<T>(var sink: MutableList<in T>?)
class OutTo<out T>(val v: List<out T>, val n: Int)
fun main() {
    println(maxBy2("pear", "fig", Comparator.naturalOrder()))
    println(firstOf(listOf(1)))
    println(starList(listOf(1)))
    println(lenSum(arrayOf("x")))
    println(finalArg(listOf("q")) + finalOutArg(listOf("r")))
    println(retWild())
    println(Holder<String>(Comparator.naturalOrder(), listOf("a")).items)
    println(Box<Int>(null).sink)
    println(OutTo(listOf(1), 2).v)
    println(mutOut(mutableListOf(1)) + cmpIn(3, 4) + nested(mutableMapOf<String, MutableList<Any>>()) + starMap(mutableMapOf<String, Any>()))
    val m = mutableMapOf<String, MutableList<Any>>()
    println(nestedIn<Any>(m) + retOutDecl().hashCode() * 0)
}
