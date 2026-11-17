interface Shape {
    val name: String
    val sides: Int?
    val label: String get() = name + "!"
}

fun main(args: Array<String>) {
    println(args.size)
}
