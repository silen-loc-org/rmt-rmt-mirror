@JvmInline
value class Flag(val bit: Int)

fun bitOf(f: Any): Int = (f as Flag).bit

fun combine(vararg flags: Any): Int = flags.fold(0) { acc, f -> acc or (1 shl (f as Flag).bit) }

fun <T> listOfAll(vararg items: T): List<T> = items.toList()

fun main() {
    println(bitOf(Flag(3)))
    println(combine())
    println(combine(Flag(1), Flag(3)))
    println(listOfAll(Flag(9), null))
}
