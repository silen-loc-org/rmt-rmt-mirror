class Outer {
    companion object {
        var n = 0
            private set(v) {
                field = v + 1
            }
        fun bump(): Int {
            n = 5
            n += 2
            n++
            return n
        }
    }

    fun write(): Int {
        return Companion.bump() + Companion.n
    }
}

fun main() {
    println(Outer().write())
    println(Outer.bump())
    println(Outer.n)
}
