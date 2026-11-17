class Plain(val seed: Int) {
    val f: () -> String = { "p" + seed }
}

fun main(args: Array<String>) {
    println(Plain(4).f())
}
