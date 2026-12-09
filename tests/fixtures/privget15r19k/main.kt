class Box {
    private var p = 4
        get() = field * 2

    fun show() = p + 1
}

fun main() {
    println(Box().show())
}
