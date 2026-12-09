class Box {
    val y = 4
        get() {
            val r = run { field + 1 }
            return r
        }

    val z = 5
        get() {
            val k = this.run { field * 2 }
            return k
        }

    fun show() = y + z
}

fun main() {
    println(Box().y)
    println(Box().z)
    println(Box().show())
}
