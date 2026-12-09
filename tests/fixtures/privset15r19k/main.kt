private var top = 1
    set(v) {
        field = v + 5
    }

class Box {
    private var n = 0
        set(v) {
            field = v + 1
        }

    fun bump() {
        n = 2
        println(n)
    }
}

fun main() {
    top = 2
    println(top)
    val b = Box()
    b.bump()
}
