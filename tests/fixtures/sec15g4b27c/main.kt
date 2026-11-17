class Box(val n: Int, val label: String) {
    constructor(count: Int) : this(count, "x") {
        println(count)
        println(count + 1)

    }
}

fun main(args: Array<String>) {
    println(Box(3).n)
}
