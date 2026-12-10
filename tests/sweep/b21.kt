// buildList and buildMap: building collections with conditional adds, nested builders, and a parser.
data class Field(val name: String, val type: String, val nullable: Boolean)

fun schema(vararg raw: String): List<Field> = buildList {
    for (r in raw) {
        val parts = r.split(":")
        if (parts.size != 2) continue
        val nullable = parts[1].endsWith("?")
        add(Field(parts[0].trim(), parts[1].trimEnd('?').trim(), nullable))
    }
    if (isEmpty()) add(Field("id", "Int", false))
}

fun index(fields: List<Field>): Map<String, Field> = buildMap {
    for (f in fields) {
        put(f.name, f)
    }
    if (size > 2) put("_count", Field("_count", "Int", false))
}

fun histogram(words: List<String>): Map<Int, List<String>> = buildMap {
    for (w in words) {
        val key = w.length
        val existing = get(key)
        if (existing == null) {
            put(key, mutableListOf(w))
        } else {
            (existing as MutableList<String>).add(w)
        }
    }
}

fun pascalRows(n: Int): List<List<Int>> = buildList {
    var row = listOf(1)
    repeat(n) {
        add(row)
        row = buildList {
            add(1)
            for (i in 1 until row.size) add(row[i - 1] + row[i])
            add(1)
        }
    }
}

fun interleave(a: List<String>, b: List<String>): List<String> = buildList {
    val n = maxOf(a.size, b.size)
    for (i in 0 until n) {
        a.getOrNull(i)?.let { add(it) }
        b.getOrNull(i)?.let { add(it.uppercase()) }
    }
}

fun main() {
    val fields = schema("name: String", "age: Int?", "bad", "tags: List")
    println(fields.size)
    fields.forEach { println("${it.name}/${it.type}/${it.nullable}") }
    println(schema().single().name)

    val idx = index(fields)
    println(idx.keys.toList())
    println(idx["age"]?.nullable)
    println(index(fields.take(1)).size)

    val h = histogram(listOf("a", "bb", "cc", "d", "eee"))
    println(h)
    println(h.values.sumOf { it.size })

    val rows = pascalRows(5)
    rows.forEach { println(it.joinToString(" ")) }
    println(rows.last().sum())

    println(interleave(listOf("x", "y", "z"), listOf("p")))
    println(interleave(emptyList(), listOf("q", "r")))

    val mixed = buildList<Any> {
        add(1)
        add("two")
        addAll(listOf(3.0, '4'))
    }
    println(mixed.map { it::class.simpleName })

    val counts = buildMap<Char, Int> {
        for (c in "mississippi") put(c, (get(c) ?: 0) + 1)
    }
    println(counts.toSortedMap())
    println(counts.maxByOrNull { it.value }?.key)
}
