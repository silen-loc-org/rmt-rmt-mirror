class Outer {
    companion object {
        @JvmField
        var hits = 0
        fun f(): Int {
            hits++
            val x = hits++
            hits = hits + 1
            hits += 4
            return x + ++hits
        }
    }
}

fun main() {
    println(Outer.f())
}
