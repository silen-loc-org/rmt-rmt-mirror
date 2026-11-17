class Box(val seed: Int) {
    val payload: String by lazy { "p" + seed }

    fun get(): String = payload
}

fun main(args: Array<String>) {
    println(Box(3).get())
}
