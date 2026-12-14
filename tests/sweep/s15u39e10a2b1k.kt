@JvmInline
value class Word(val text: String)

fun <T> pick(x: T): T = x

fun label(w: Word?): String = "w=$w"

fun show(w: Word?) {
    println(label(w))
    println(pick<Word?>(w))
    println(w?.let { it })
}

fun main() {
    println(listOf<Word?>(Word("a"), null).map { it })
    println(listOf<Word?>(Word("b"), null).filter { it != null })
    listOf<Word?>(null, Word("c")).forEach { println(it) }
    val arr = arrayOf<Word?>(Word("d"), null)
    println(arr.toList())
    println(arr.map { it })
    val m = mutableListOf<Word?>(Word("f"))
    m.add(null)
    println(m)
    val counts = listOf<Word?>(Word("a"), null, Word("a"), null).groupingBy { it }.eachCount()
    println(counts)
    println(counts.keys.filterNotNull())
    show(null)
    show(Word("e"))
}
