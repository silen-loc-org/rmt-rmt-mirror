class Outer {
    companion object {
        var n: Int = 1
            set(value) {
                field = value * 2
            }
        var p = 0
            private set
        fun bump(): Int {
            p = 5
            p += 2
            p++
            n = 7
            n++
            n += 3
            return p + n
        }
    }

    fun write(): Int {
        Companion.n = 9
        Companion.n += 1
        return Companion.n
    }
}

fun main() {
    Outer.n = 4
    println(Outer.n)
    println(Outer.bump())
    println(Outer().write())
    println(Outer.p)
}
