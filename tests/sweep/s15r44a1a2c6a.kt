// A companion inside an interface with `by lazy` properties: an `Int` and a `String` read from the companion and
// from `main`, the lazy initializer runs once. Row 15r44a1a2c6a.
interface I {
    companion object {
        val z: Int by lazy { println("init z"); 5 }
        fun twice(): Int = z + z
    }
}

interface J {
    companion object {
        val s: String by lazy { "hi" }
    }
}

fun main() {
    println(I.twice())
    println(I.z)
    println(J.s + J.s)
}
