interface Named {
    val name: String
    fun label(): String = "<$name>"
}

interface Scored {
    fun score(): Int
    fun grade(): Char = when {
        score() >= 90 -> 'A'
        score() >= 75 -> 'B'
        else -> 'C'
    }
}

object Clock {
    var ticks = 0
    fun tick(): Int = ++ticks
}

class Student(val id: Int, override val name: String, private val marks: IntArray) : Named, Scored {
    companion object {
        const val PASS = 50
        const val MAX_MARK = 100
        const val LABEL_PREFIX = "stu"

        @JvmField
        var created = 0

        private val registry = LinkedHashMap<Int, Student>()

        @JvmStatic
        fun of(id: Int, name: String, vararg m: Int): Student {
            created++
            val s = Student(id, name, m)
            registry[id] = s
            return s
        }

        fun lookup(id: Int): Student? = registry[id]

        fun bestOf(vararg ss: Student): Student? = ss.maxByOrNull { it.score() }

        fun passing(): List<String> = registry.values.filter { it.passes() }.map { it.name }
    }

    override fun score(): Int = if (marks.isEmpty()) 0 else marks.sum() / marks.size

    fun passes(): Boolean = score() >= PASS

    override fun label(): String = "$LABEL_PREFIX-$id ${super.label()}"
}

fun <T> both(nm: String, sc: Int, use: (Named, Scored) -> T): T {
    val o = object : Named, Scored {
        override val name: String = nm
        override fun score(): Int = sc + Student.PASS / 10
        val tag = "anon:$nm"
    }
    println(o.tag)
    return use(o, o)
}

fun gradeHistogram(list: List<Scored>): String {
    val counts = IntArray(3)
    for (s in list) {
        when (s.grade()) {
            'A' -> counts[0]++
            'B' -> counts[1]++
            else -> counts[2]++
        }
    }
    return "A=${counts[0]} B=${counts[1]} C=${counts[2]}"
}

abstract class Account(val owner: String) {
    abstract val fee: Int
    open fun charge(amount: Int): Int = amount + fee
    companion object Factory {
        @JvmStatic
        fun basic(owner: String): Account = Basic(owner)
        const val DEFAULT_FEE = 2
    }
}

class Basic(owner: String) : Account(owner) {
    override val fee: Int = DEFAULT_FEE
}

class Premium(owner: String, override val fee: Int) : Account(owner) {
    override fun charge(amount: Int): Int = super.charge(amount) - 1
}

fun main() {
    val ann = Student.of(1, "Ann", 90, 95, 88)
    val ben = Student.of(2, "Ben", 40, 55)
    val cal = Student.of(3, "Cal", 70, 80, 60)
    Student.of(4, "Dot")
    println(Student.created)
    println(ann.label())
    println(ben.label())
    println(cal.grade() to cal.score())
    println(Student.lookup(2)?.passes())
    println(Student.lookup(9)?.name)
    println(Student.bestOf(ann, ben, cal)?.name)
    println(Student.passing())
    println(Student.MAX_MARK - Student.PASS)

    println(both("zed", 70) { n, s -> "${n.label()} ${s.grade()} ${s.score()}" })
    println(both("yan", 90) { n, s -> n.name.length + s.score() })

    val all: List<Scored> = listOf(ann, ben, cal, Student.of(5, "Eli", 100))
    println(gradeHistogram(all))
    println(all.map { it.grade() }.joinToString(""))

    println(Clock.tick() + Clock.tick() * 10)
    println(Clock.ticks)

    val accts = listOf(Account.basic("x"), Premium("y", 5), Basic("z"))
    println(accts.map { it.charge(100) })
    println(Account.DEFAULT_FEE + Account.basic("q").fee)
    println(accts.map { it.owner.uppercase() })

    val anon = object : Named {
        override val name = "anon"
        override fun label() = "[${super.label()}]"
    }
    println(anon.label())
}
