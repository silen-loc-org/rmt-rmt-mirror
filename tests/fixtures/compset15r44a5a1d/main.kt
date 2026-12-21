class Outer {
    companion object {
        var n = 0
            private set(v) {
                field = v + 1
            }
        var m = 0
            private set(v) {
                field = v * 2
            }
        fun bump(): Int {
            n++
            val old = n++
            val now = ++m
            m += 3
            return old + now + n + m
        }
    }
}

fun main() {
    println(Outer.bump())
    println(Outer.Companion.n)
}
