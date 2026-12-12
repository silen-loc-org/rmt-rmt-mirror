// A companion's `private` user-class delegate: `private var y: Int by Counter()`, read and written from the
// companion's own `bump` and from `main` through the companion's public member. Row 15r44a1a5a1.
class Counter {
    private var n: Int = 0
    operator fun getValue(thisRef: Any?, property: Any?): Int = n
    operator fun setValue(thisRef: Any?, property: Any?, value: Int) {
        n = value
    }
}

class Comp {
    companion object {
        private var y: Int by Counter()
        fun bump(): Int {
            y = y + 1
            return y
        }
    }
}

fun main() {
    println(Comp.bump())
    println(Comp.bump())
}
