fun <T> vs(vararg xs: T): Int = xs.size
fun f1(): List<CharSequence> = listOf("x", StringBuilder())
fun f2(): List<Number> = listOf(1, 2.5f, 3L)
fun f3(items: List<CharSequence>) = items.size
fun f4(items: List<out CharSequence>) = items.size
fun f5(items: List<out Number>) = items.size
fun f6(sb: StringBuilder, s: String): List<CharSequence> = listOf(s, sb)
fun f7(): List<Number> = listOf(1, 2.5)
fun f8(): List<Comparable<*>> = listOf(1, "a")
fun main() {
    println(f1().size + f2().size + f6(StringBuilder(), "a").size + f7().size + f8().size)
    f3(listOf("x", StringBuilder()))
    f4(listOf("x", StringBuilder()))
    f5(listOf(1, 2.5f, 3L))
    println(vs("x", StringBuilder()))
}
