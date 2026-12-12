// A companion with `Map` delegates: an `Int` `val` and a `String` `val` through `mapOf`, read from the companion's
// own members and from `main`. Row 15r44a1a5a2.
class Comp {
    companion object {
        val m: Int by mapOf("a" to 1, "b" to 2)
        val s: String by mapOf("k" to "v")
        fun get(): Int = m + 1
        fun label(): String = s + "!"
    }
}

fun main() {
    println(Comp.m)
    println(Comp.get())
    println(Comp.label())
}
