// A companion's `var` properties delegated to a `MutableMap`: an `Int` and a `String` read and written from the companion's
// `bump` and from `main`. Row 15r44a1a5a2a.
class Comp {
    companion object {
        var m: Int by mutableMapOf<String, Int>("m" to 1)
        var s: String by mutableMapOf<String, String>("s" to "a")
        fun bump(): Int {
            m = m + 1
            s = s + "!"
            return m
        }
    }
}

fun main() {
    println(Comp.bump())
    println(Comp.m)
    println(Comp.s)
    Comp.m = 7
    println(Comp.bump())
}
