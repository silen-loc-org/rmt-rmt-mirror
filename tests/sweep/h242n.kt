class Point3(val x: Int, val y: Int, val z: Int) {
    override fun equals(other: Any?): Boolean {
        if (this === other) return true
        if (other !is Point3) return false
        return x == other.x && y == other.y && z == other.z
    }

    override fun hashCode(): Int = 31 * (31 * x + y) + z

    override fun toString(): String = "($x,$y,$z)"

    operator fun plus(o: Point3): Point3 = Point3(x + o.x, y + o.y, z + o.z)

    companion object {
        fun origin() = Point3(0, 0, 0)

        fun parse(s: String): Point3 {
            val (a, b, c) = s.split(",").map { it.trim().toInt() }
            return Point3(a, b, c)
        }
    }
}

object IdGen {
    private var next = 100
    val issued = mutableListOf<Int>()

    fun nextId(): Int {
        val id = next++
        issued += id
        return id
    }
}

class CaseInsensitiveKey(val text: String) {
    override fun equals(other: Any?) = other is CaseInsensitiveKey && other.text.equals(text, ignoreCase = true)

    override fun hashCode() = text.lowercase().hashCode()

    override fun toString() = text
}

class Registry private constructor(private val entries: MutableMap<String, Int>) {
    fun register(name: String): Int = entries.getOrPut(name) { IdGen.nextId() }
    fun size(): Int = entries.size

    companion object {
        fun empty(): Registry = Registry(HashMap())
        fun from(names: List<String>): Registry {
            val r = empty()
            names.forEach { r.register(it) }
            return r
        }
    }
}

fun main() {
    val field = HashMap<Point3, String>()
    field[Point3(1, 2, 3)] = "tree"
    field[Point3.origin()] = "start"
    println(field[Point3.parse("1, 2, 3")])
    println(field[Point3(0, 0, 0)])
    println(field.containsKey(Point3(3, 2, 1)))
    field[Point3(1, 2, 3)] = "rock"
    println("size=${field.size} tree=${field[Point3(1, 2, 3)]}")

    val seen = HashSet<Point3>()
    val path = listOf(Point3(0, 0, 1), Point3(0, 1, 1), Point3(0, 0, 1))
    for (p in path) {
        if (!seen.add(p)) println("revisit $p")
    }
    println("unique steps: ${seen.size}")
    println(Point3(1, 1, 1) + Point3(2, 0, -1))

    val counts = HashMap<CaseInsensitiveKey, Int>()
    for (w in listOf("Kotlin", "KOTLIN", "java", "Kotlin", "Java")) {
        counts[CaseInsensitiveKey(w)] = (counts[CaseInsensitiveKey(w)] ?: 0) + 1
    }
    println(counts.entries.map { "${it.key}:${it.value}" }.sortedBy { it.lowercase() })

    val a = IdGen.nextId()
    val b = IdGen.nextId()
    println("ids $a $b issued=${IdGen.issued}")

    val reg = Registry.from(listOf("x", "y", "x"))
    println("registry size ${reg.size()} next=${reg.register("z")} ${reg.register("x")}")
    println(Point3(4, 5, 6) == Point3(4, 5, 6))
    println(Point3(4, 5, 6) === Point3(4, 5, 6))
}
