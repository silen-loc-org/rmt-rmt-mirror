// An editor with undo and redo: a Command interface with default methods, classes that implement it with
// captured state, a History with two stacks, a macro command built from a list, and a text buffer class.
interface Command {
    val label: String
    fun apply(doc: Doc)
    fun undo(doc: Doc)
    fun describe(): String = "cmd:$label"
}

class Doc {
    val lines = mutableListOf<String>()
    override fun toString(): String = lines.joinToString("/")
}

class Append(private val text: String) : Command {
    override val label = "append"
    override fun apply(doc: Doc) {
        doc.lines.add(text)
    }

    override fun undo(doc: Doc) {
        doc.lines.removeAt(doc.lines.lastIndex)
    }
}

class Replace(private val index: Int, private val text: String) : Command {
    private var previous: String? = null
    override val label: String get() = "replace@$index"

    override fun apply(doc: Doc) {
        previous = doc.lines[index]
        doc.lines[index] = text
    }

    override fun undo(doc: Doc) {
        doc.lines[index] = previous ?: error("never applied")
    }

    override fun describe(): String = super.describe() + "(" + text + ")"
}

class Macro(private val parts: List<Command>, override val label: String = "macro") : Command {
    override fun apply(doc: Doc) = parts.forEach { it.apply(doc) }

    override fun undo(doc: Doc) {
        for (p in parts.asReversed()) p.undo(doc)
    }
}

class History(private val doc: Doc) {
    private val done = ArrayDeque<Command>()
    private val undone = ArrayDeque<Command>()

    fun run(c: Command) {
        c.apply(doc)
        done.addLast(c)
        undone.clear()
    }

    fun undo(): Boolean {
        val c = done.removeLastOrNull() ?: return false
        c.undo(doc)
        undone.addLast(c)
        return true
    }

    fun redo(): Boolean {
        val c = undone.removeLastOrNull() ?: return false
        c.apply(doc)
        done.addLast(c)
        return true
    }

    fun labels(): List<String> = done.map { it.describe() }
}

fun main() {
    val doc = Doc()
    val h = History(doc)
    h.run(Append("alpha"))
    h.run(Append("beta"))
    h.run(Replace(0, "ALPHA"))
    println(doc)
    println(h.labels())
    h.undo()
    println(doc)
    h.undo()
    println(doc)
    println(h.redo())
    println(doc)
    h.run(Append("gamma"))
    println(h.redo())
    println(doc)
    val m = Macro(listOf(Append("x"), Append("y"), Replace(1, "Y")))
    h.run(m)
    println(doc)
    println(m.describe())
    h.undo()
    println(doc)
    while (h.undo()) {
        // unwind everything
    }
    println(doc)
    println(doc.lines.isEmpty())
    println(h.redo() to h.labels().size)
    println(Append("q").label + " " + Replace(3, "z").label)
}
