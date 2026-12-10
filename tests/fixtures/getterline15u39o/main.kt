interface Labelled {
    val label: String
        get() = "labelled:" + tag()

    fun tag(): String
}

interface Split {
    val split: String
        get()
            = "split:" + tag()
    val spread: String
        get() =
            "spread:" +
                tag()
    val size2: Int
        get() = listOf(
            1,
            2
        ).size
    val oneLine: Int get() = 4 + 5
    fun tag(): String
}

class Account(private val owner: String) : Labelled, Split {
    override fun tag(): String = owner
}

fun main() {
    val a = Account("ann")
    println(a.label)
    println(a.split)
    println(a.spread)
    println(a.size2)
    println(a.oneLine)
}
