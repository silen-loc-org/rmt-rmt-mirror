class Box(val n: Int) {
    fun get(): String = "n$n"
}

fun make(): Box = Box(4)

fun useIt(box: Box): () -> String = box::get

fun main() {
    val b = Box(3)
    println(useIt(b)() + useIt(make())())
}
