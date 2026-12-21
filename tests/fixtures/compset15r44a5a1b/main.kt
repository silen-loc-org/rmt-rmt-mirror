class Outer {
    companion object {
        var n = 0
            private set(v) {
                field = v + field
            }
        fun bump(): Int {
            n = 5
            return n
        }
    }

    fun write(): Int {
        Companion.n = 9
        Companion.n += 1
        return Companion.n
    }
}

fun main() {
    println(Outer().write())
    println(Outer.bump())
}
