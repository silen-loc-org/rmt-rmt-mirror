val p: Int
    get() {
        var c = 1
        val g = { c = 2 }
        g()
        return c
    }
fun main() { println(p) }
