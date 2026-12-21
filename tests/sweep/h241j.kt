fun String.initials(): String = split(" ").filter { it.isNotEmpty() }.map { it[0].uppercaseChar() }.joinToString("")

fun String.isPalindrome(): Boolean {
    val cleaned = filter { it.isLetterOrDigit() }.lowercase()
    return cleaned == cleaned.reversed()
}

val Int.isEven: Boolean
    get() = this % 2 == 0

val String.wordCount: Int
    get() = if (isBlank()) 0 else trim().split(Regex("\\s+")).size

fun <T> List<T>.secondOrNull(): T? = if (size >= 2) this[1] else null

fun Int.times3(): Int = this * 3

class Temperature(val celsius: Double) {
    val fahrenheit: Double
        get() = celsius * 9 / 5 + 32

    fun warmer(by: Double): Temperature = Temperature(celsius + by)
}

fun Temperature.describe(): String = when {
    celsius < 0 -> "freezing"
    celsius < 20 -> "cool"
    else -> "warm"
}

class Person(var name: String, var age: Int) {
    override fun toString(): String = "Person($name, $age)"
}

fun main() {
    println("Ada Byron Lovelace".initials())
    println("A man, a plan, a canal: Panama".isPalindrome())
    println("hello".isPalindrome())
    println((1..6).filter { it.isEven })
    println("  the quick  brown fox ".wordCount)
    println(listOf("x").secondOrNull())
    println(listOf(4, 5, 6).secondOrNull())
    println(7.times3())

    val t = Temperature(15.0)
    println("${t.fahrenheit} ${t.describe()} ${t.warmer(10.0).describe()}")

    val p = Person("Kim", 30).apply {
        age += 1
        name = name.uppercase()
    }
    println(p)

    val len = "scope".let { it.length * 2 }
    println(len)

    val names = mutableListOf<String>()
    val built = names.also { it.add("first") }.also { it.add("second") }
    println(built)

    val msg = with(StringBuilder()) {
        append("a")
        append(1)
        toString()
    }
    println(msg)

    val result = run {
        val x = 4
        x * x + 1
    }
    println(result)

    val age = Person("Lee", 9).run { age * 10 }
    println(age)
    println(3.times3().isEven)
}
