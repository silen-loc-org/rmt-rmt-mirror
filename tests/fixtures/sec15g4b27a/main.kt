class Tags(val items: List<String>) {
    constructor(vararg names: String) : this(names.toList())
}

fun main(args: Array<String>) {
    println(Tags("a", "b").items)
    println(Tags(listOf("c")).items)
}
