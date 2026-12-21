class Outer {
    companion object {
        private var n = 0
            set(v) {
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
        Companion.n = 9
        return Companion.bump()
    }
}

fun main() {
    println(Outer().write())
    println(Outer.bump())
}
