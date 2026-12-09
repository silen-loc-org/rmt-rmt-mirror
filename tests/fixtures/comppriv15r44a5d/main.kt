class Outer {
    private companion object {
        var n = 4
        val base = 6
    }

    fun show(): Int {
        n += 1
        return n + base
    }
}

fun main() {
    println(Outer().show())
}
