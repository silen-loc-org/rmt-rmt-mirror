typealias Local<T> = Set<T>

fun first(b: Box<String>): String = b[0]

fun make(): Box<Int> = listOf(7)

fun flip(p: Swap<Int, String>): Swap<String, Int> = Pair(p.second, p.first)

fun name(n: Name): Name = n + "!"

fun local(s: Local<Int>): Int = s.size

fun <T> wrap(x: T): Box<T> = listOf(x)

fun size(b: Box<Int>): Int = b.size

fun main() {
    println(wrap("w"))
    println(size(make()))
    println(first(listOf("x")))
    println(make())
    println(flip(Pair("a", 1)))
    println(name("z"))
    println(local(setOf(1, 2)))
}
