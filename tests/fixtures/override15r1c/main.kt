interface Named {
    val label: String
}

class Tagged(val seed: Int) : Named {
    override val label: String by lazy { "tag" + seed }
}

fun main(args: Array<String>) {
    println(Tagged(5).label)
}
