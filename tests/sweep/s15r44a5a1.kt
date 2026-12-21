class Outer {
    companion object {
        private var a = 0
            set(v) {
                field = v + 1
            }
        var m = 0
            private set(v) {
                field = v * 2 + field
            }
        fun bump(): Int {
            a = 3
            a += 4
            a++
            m++
            val old = m++
            val now = ++m
            m += 3
            return a + old + now + m
        }
    }

    fun write(): Int {
        Companion.m = 5
        Companion.m += 1
        return Companion.bump() + Companion.m
    }
}

fun main() {
    println(Outer().write())
    println(Outer.bump())
}
