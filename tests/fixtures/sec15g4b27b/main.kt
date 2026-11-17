class Box(val n: Int, val label: String) {
    constructor(text: String) : this(text.length, text)
    constructor(count: Int) : this(count, "x") {
        println(count)
    }
}

fun main(args: Array<String>) {
    println(Box("abc").label)
    println(Box(3).n)
}
