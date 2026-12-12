// A companion with a `Map` delegate: `val m: Int by map` (`Map<String, Int>.getValue`), read from the companion and from
// `main`. Row 15r44a1a5a2.
class Comp {
    companion object {
        val m: Int by mapOf("a" to 1, "b" to 2)
        fun get(): Int = m
    }
}

fun main() {
    println(Comp.m)
    println(Comp.get())
}
