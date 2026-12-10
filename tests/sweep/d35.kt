// Char boxing through generic containers: frequency tables, Char pairs, sorting and generic reducers.
@JvmInline
value class Glyph(val c: Char)

fun <T> frequencies(xs: Iterable<T>): Map<T, Int> {
    val out = LinkedHashMap<T, Int>()
    for (x in xs) out[x] = (out[x] ?: 0) + 1
    return out
}

fun <T : Comparable<T>> topK(counts: Map<T, Int>, k: Int): List<Pair<T, Int>> =
    counts.entries.sortedWith(compareByDescending<Map.Entry<T, Int>> { it.value }.thenBy { it.key })
        .take(k)
        .map { it.key to it.value }

fun shift(c: Char, by: Int): Char = if (c.isLetter()) ('a' + (c - 'a' + by + 26) % 26) else c

fun <T> lastOf(xs: List<T>): T? = xs.lastOrNull()

fun main() {
    val text = "hello world"
    val letters = text.filter { it != ' ' }.toList()
    println(letters)
    println(frequencies(letters))
    println(topK(frequencies(letters), 3))
    println(topK(frequencies(text.split(' ')), 5))
    println(frequencies(letters.map { Glyph(it) }).size)
    println(frequencies(listOf(Glyph('x'), Glyph('x'))))

    val shifted = text.map { shift(it, 3) }
    println(shifted)
    println(shifted.joinToString(""))
    println(text.map { shift(it, -1) }.joinToString(""))

    val pairs: List<Pair<Char, Int>> = listOf('z' to 1, 'a' to 2)
    println(pairs)
    println(pairs.sortedBy { it.first })
    println(pairs.maxByOrNull { it.second })
    println(lastOf(pairs)?.first)
    println(lastOf(listOf<Char>()))
    val digits = "40213".map { it.digitToInt() }
    println(digits)
    println(digits.sum())
    val glyphs = "xyz".map { Glyph(it) }
    println(glyphs)
    println(glyphs.map { it.c.code })
    println(glyphs.maxByOrNull { it.c })
    val charSet = "banana".toSet()
    println(charSet.sorted())
    println(charSet.map { it.code }.sum())
    val upperMap = mapOf('a' to 'A', 'b' to 'B')
    println(upperMap)
    println("abcab".map { upperMap[it] ?: it })
    println(upperMap.entries.map { "${it.key}->${it.value}" })
    val nullableChars: List<Char?> = listOf('p', null, 'q')
    println(nullableChars)
    println(nullableChars.filterNotNull().joinToString(""))
    println(nullableChars.map { it?.code })
    println(nullableChars.indexOf('q'))
    println(nullableChars.contains(null))
    val grid = listOf(listOf('#', '.'), listOf('.', '#'))
    println(grid)
    println(grid.map { row -> row.count { it == '#' } })
    println(grid.flatten().groupBy { it })
    println(frequencies(grid.flatten()))
    println(Glyph('!') == Glyph('!'))
    println(setOf(Glyph('a'), Glyph('a'), Glyph('b')).size)
}
