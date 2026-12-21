enum class State { IDLE, RUNNING, PAUSED, DONE }

sealed interface Event
object Start : Event
object Pause : Event
object Resume : Event
data class Finish(val code: Int) : Event

class Machine {
    var state: State = State.IDLE
        private set
    val history = mutableListOf<String>()
    var exitCode = 0
        private set

    fun dispatch(e: Event): Boolean {
        val next: State? = when {
            state == State.IDLE && e == Start -> State.RUNNING
            state == State.RUNNING && e == Pause -> State.PAUSED
            state == State.PAUSED && e == Resume -> State.RUNNING
            (state == State.RUNNING || state == State.PAUSED) && e is Finish -> {
                exitCode = e.code
                State.DONE
            }
            else -> null
        }
        history.add("${state.name.first()}>${next?.name?.first() ?: 'x'}")
        if (next == null) return false
        state = next
        return true
    }
}

sealed class Json {
    data class JNum(val v: Double) : Json()
    data class JStr(val s: String) : Json()
    data class JArr(val items: List<Json>) : Json()
    data class JObj(val fields: Map<String, Json>) : Json()
    object JNull : Json()
}

fun render(j: Json): String = when (j) {
    is Json.JNum -> if (j.v == Math.floor(j.v)) j.v.toLong().toString() else j.v.toString()
    is Json.JStr -> "\"" + j.s + "\""
    is Json.JArr -> j.items.joinToString(",", "[", "]") { render(it) }
    is Json.JObj -> j.fields.entries.joinToString(",", "{", "}") { (k, v) -> "\"$k\":${render(v)}" }
    Json.JNull -> "null"
}

fun depth(j: Json): Int = when (j) {
    is Json.JArr -> 1 + (j.items.maxOfOrNull { depth(it) } ?: 0)
    is Json.JObj -> 1 + (j.fields.values.maxOfOrNull { depth(it) } ?: 0)
    else -> 0
}

class Tokenizer(private val src: String) {
    private var pos = 0
    fun tokens(): List<String> {
        val out = ArrayList<String>()
        while (pos < src.length) {
            val c = src[pos]
            when {
                c.isWhitespace() -> pos++
                c.isDigit() -> {
                    val start = pos
                    while (pos < src.length && src[pos].isDigit()) pos++
                    out.add(src.substring(start, pos))
                }
                else -> {
                    out.add(c.toString())
                    pos++
                }
            }
        }
        return out
    }
}

fun main() {
    val m = Machine()
    val events = listOf(Pause, Start, Pause, Resume, Start, Finish(3), Finish(9))
    for (e in events) {
        val ok = m.dispatch(e)
        println("${e::class.simpleName} ok=$ok state=${m.state}")
    }
    println(m.history.joinToString(" "))
    println("exit=${m.exitCode}")

    val doc = Json.JObj(
        mapOf(
            "name" to Json.JStr("rmt"),
            "ver" to Json.JNum(2.5),
            "tags" to Json.JArr(listOf(Json.JNum(1.0), Json.JNull, Json.JArr(emptyList()))),
            "n" to Json.JNum(7.0)
        )
    )
    println(render(doc))
    println(depth(doc))
    println(render(Json.JArr(listOf(Json.JStr("a\"b")))))

    println(Tokenizer("12+(345 * 6)").tokens())
    val tokens = Tokenizer("1 22 333").tokens()
    println(tokens.map { it.length }.sum())
}
