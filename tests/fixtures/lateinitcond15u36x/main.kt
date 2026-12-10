// Row 15u36x: `::name.isInitialized` of a `lateinit` field of `this`, read as a condition: `&&` of two checks is a
// jump on each backing field (`getfield; ifnull`), an `if` on it jumps too, and a single check as a value is
// `ifnull; iconst_1; goto; iconst_0`. Derived from kotlinc output.
class Config {
    lateinit var name: String
    lateinit var size: String

    fun ready(): Boolean = ::name.isInitialized && ::size.isInitialized
    fun one(): Int = if (::name.isInitialized) 1 else 0
    fun either(): Boolean = ::name.isInitialized || ::size.isInitialized
    fun single(): Boolean = ::name.isInitialized
}

fun main() {
    val c = Config()
    println(c.ready())
    println(c.one())
    println(c.either())
    println(c.single())
    c.name = "x"
    c.size = "big"
    println(c.ready() && c.size.length == 3)
    println(c.one())
}
