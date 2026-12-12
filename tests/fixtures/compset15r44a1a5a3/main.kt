// A class's companion with a user-class delegate that has a `private set`: `var y: Int by Counter()` with the
// setter private, read from the companion's `bump` and from `main` through the public getter. Row 15r44a1a5a3.
class Counter {
    private var n: Int = 0
    operator fun getValue(thisRef: Any?, property: Any?): Int = n
    operator fun setValue(thisRef: Any?, property: Any?, value: Int) {
        n = value
    }
}

class Comp {
    companion object {
        var y: Int by Counter()
            private set
        fun bump(): Int {
            y = y + 1
            return y
        }
    }
}

fun main() {
    println(Comp.bump())
    println(Comp.y)
}
