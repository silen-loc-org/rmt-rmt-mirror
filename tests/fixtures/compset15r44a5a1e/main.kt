class Outer {
    companion object {
        private var n = 0
            set(v) {
                field = v + 1
            }
        fun bump(): Int {
            n++
            val old = n++
            val now = ++n
            return old + now + n
        }
    }
}

fun main() {
    println(Outer.bump())
}
