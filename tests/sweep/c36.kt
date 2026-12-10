// Parsing key-value records: lateinit and lazy in a parser, nullable chains, `when` with ranges, and Char and String parsing.
class RecordParser(private val schema: Map<String, Char>) {
    lateinit var lastError: String
    private val errors = mutableListOf<String>()
    val fieldCount: Int by lazy { schema.size }

    fun parse(line: String): Map<String, Any>? {
        val out = LinkedHashMap<String, Any>()
        for (part in line.split(';')) {
            val (key, raw) = part.split('=', limit = 2).let {
                if (it.size == 2) it[0].trim() to it[1].trim() else null to ""
            }
            if (key == null) {
                fail("no '=' in '$part'")
                return null
            }
            val kind = schema[key]
            if (kind == null) {
                fail("unknown key $key")
                return null
            }
            val value: Any? = when (kind) {
                'i' -> raw.toIntOrNull()
                'b' -> when (raw.lowercase()) {
                    "y", "yes" -> true
                    "n", "no" -> false
                    else -> null
                }
                's' -> raw.ifEmpty { null }
                else -> null
            }
            if (value == null) {
                fail("bad $kind value for $key: '$raw'")
                return null
            }
            out[key] = value
        }
        return out
    }

    private fun fail(msg: String) {
        lastError = msg
        errors += msg
    }

    fun errorCount(): Int = errors.size
}

fun grade(score: Int): Char = when (score) {
    in 90..100 -> 'A'
    in 75 until 90 -> 'B'
    in 50..74 -> 'C'
    in Int.MIN_VALUE..49 -> 'F'
    else -> '?'
}

fun main() {
    val parser = RecordParser(mapOf("name" to 's', "age" to 'i', "member" to 'b'))
    println("fields=${parser.fieldCount}")
    val lines = listOf(
        "name=Ada; age=36; member=yes",
        "name=Bo; age=x; member=no",
        "name=; age=7; member=n",
        "name=Cy; age=12; color=red",
        "name=Di; age 9; member=y",
        "age=41;name=Ed;member=NO",
    )
    for (line in lines) {
        val rec = parser.parse(line)
        println(if (rec == null) "rejected: ${parser.lastError}" else "ok: $rec")
    }
    println("errors=${parser.errorCount()}")

    val ages = listOf(91, 75, 74, 49, 120, -3).map { grade(it) }
    println(ages.joinToString(""))
    println(grade(50) to grade(89))
    println(('a'..'e').toList().joinToString(""))
    println(('a'..'e').step(2).map { it.uppercaseChar() })
    println("3,4,x,10".split(',').mapNotNull { it.toIntOrNull() }.sum())
    println("key:value:more".split(':', limit = 2))
    println("  spaced  out ".trim().split(' ').filter { it.isNotEmpty() })
    println("abc".toList().reversed().joinToString(""))
    println("tEST".replaceFirstChar { it.uppercaseChar() })
    println("a1b2c3".filter { it.isDigit() }.map { it - '0' }.sum())
    println("hello"[1].isLetter() && "hello".getOrNull(9) == null)
}
