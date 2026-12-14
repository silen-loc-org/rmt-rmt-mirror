@JvmInline
value class Word(val text: String)

fun <T> id(x: T): T = x

fun show(w: Word?) {
    println("t=$w")
    println(w)
    println(id<Word?>(w))
}

fun main() {
    println(listOf<Word?>(Word("a"), null).map { it })
    println(listOf<Word?>(Word("b"), null).filter { it != null })
    listOf<Word?>(null, Word("c")).forEach { println(it) }
    val arr = arrayOf<Word?>(Word("d"), null)
    println(arr.toList())
    println(arr.map { it })
    println(mutableListOf<Word?>(null, Word("f")))
    println(listOf<Word?>(null, Word("g")).map { it?.text })
    val m = mutableListOf<Word?>(Word("f"))
    m.add(null)
    m.add(Word("g"))
    println(m)
    val nullableCounts = listOf<Word?>(Word("a"), null, Word("a"), null).groupingBy { it }.eachCount()
    println(nullableCounts)
    println(nullableCounts.keys.filterNotNull())
    show(null)
    show(Word("e"))
}
