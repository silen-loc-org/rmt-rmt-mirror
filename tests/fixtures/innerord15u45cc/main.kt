class Holder<T>(val f: (T) -> Int) {
    fun run(x: T): Int = f(x)
}
fun sz(i: Int): Int = i + 1
fun main() {
    println(listOf(1).map { Holder<Int>(::sz).run(it) })
    println(Holder<Int>(::sz).run(2))
}
