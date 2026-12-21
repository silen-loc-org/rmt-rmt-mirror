import java.util.TreeMap

interface Repo<K : Comparable<K>, V> {
    fun all(): Map<K, V>
    fun keyOf(v: V): K

    fun find(k: K): V? = all()[k]

    fun findAll(pred: (V) -> Boolean): List<V> = all().values.filter(pred)

    fun topBy(n: Int, sel: (V) -> Int): List<V> = all().values.sortedByDescending(sel).take(n)

    fun <R> summarize(f: (Collection<V>) -> R): R = f(all().values)

    fun keysSorted(): List<K> = all().keys.sorted()
}

data class Book(val isbn: String, val title: String, val pages: Int, val rating: Double)

class MemRepo(books: List<Book>) : Repo<String, Book> {
    private val store = TreeMap<String, Book>()

    init {
        books.forEach { store[keyOf(it)] = it }
    }

    override fun all(): Map<String, Book> = store

    override fun keyOf(v: Book): String = v.isbn
}

interface Stamped {
    val stamp: Long
    fun age(now: Long): Long = now - stamp
}

interface Taggable<T : Taggable<T>> {
    fun tags(): Set<String>
    fun withTag(t: String): T
    fun withTags(vararg ts: String): T = ts.fold(self()) { acc, t -> acc.withTag(t) }
    fun self(): T
}

data class Note(val text: String, override val stamp: Long, val tagSet: Set<String> = emptySet()) :
    Stamped, Taggable<Note> {
    override fun tags(): Set<String> = tagSet
    override fun withTag(t: String): Note = copy(tagSet = tagSet + t)
    override fun self(): Note = this
}

interface Pipeline<I, O> {
    fun run(i: I): O

    fun <P> then(next: Pipeline<O, P>): Pipeline<I, P> = object : Pipeline<I, P> {
        override fun run(i: I): P = next.run(this@Pipeline.run(i))
    }
}

fun <A, B> lift(f: (A) -> B): Pipeline<A, B> = object : Pipeline<A, B> {
    override fun run(i: A): B = f(i)
}

fun <T : Stamped> oldest(items: Collection<T>, now: Long): T? = items.maxByOrNull { it.age(now) }

fun main() {
    val repo = MemRepo(
        listOf(
            Book("b-3", "Gamma", 310, 4.1),
            Book("b-1", "Alpha", 120, 4.8),
            Book("b-2", "Beta", 455, 3.9),
            Book("b-4", "Delta", 98, 4.8),
        )
    )
    println(repo.keysSorted())
    println(repo.find("b-2")?.title)
    println(repo.find("zz")?.title)
    println(repo.findAll { it.rating > 4.0 }.map { it.title })
    println(repo.topBy(2) { it.pages }.map { it.title })
    println(repo.summarize { vs -> vs.sumOf { it.pages } })
    println(repo.summarize { vs -> vs.map { it.rating }.maxOrNull() })

    val notes = listOf(
        Note("buy milk", 100L),
        Note("ship it", 250L, setOf("work")),
        Note("call mom", 40L),
    )
    println(notes.map { it.age(300L) })
    println(oldest(notes, 300L)?.text)
    val tagged = notes[0].withTags("home", "urgent", "home")
    println(tagged.tags().sorted())
    println(notes[1].withTag("x").tags())
    println(notes[2].self().text)

    val parse = lift { s: String -> s.trim() }
    val len = parse.then(lift { it.length })
    val doubled = len.then(lift { it * 2 }).then(lift { "d=$it" })
    println(doubled.run("  hello  "))
    println(listOf(" a ", "bbb ").map { len.run(it) })

    val pipeline2: Pipeline<List<Int>, Int> = lift { xs: List<Int> -> xs.filter { it % 2 == 0 } }
        .then(lift { ys -> ys.sumOf { it * it } })
    println(pipeline2.run((1..6).toList()))
}
