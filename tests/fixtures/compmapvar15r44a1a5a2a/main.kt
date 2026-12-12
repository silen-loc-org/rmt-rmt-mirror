// A companion of a class with a `var` property delegated to a `MutableMap`: read and written from the companion's
// `bump` and from `main`. Row 15r44a1a5a2a.
class Comp {
    companion object {
        var m: Int by mutableMapOf<String, Int>("m" to 1)
        fun bump(): Int {
            m = m + 1
            return m
        }
    }
}

fun main() {
    println(Comp.bump())
    println(Comp.m)
}
