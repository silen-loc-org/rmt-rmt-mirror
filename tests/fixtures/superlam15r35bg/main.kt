class Req(val text: String)

open class Base(val make: ((String) -> String) -> (String) -> String)

class Derived(tag: String) : Base(make = { next -> { next(Req(it).text) + tag } })

fun main() {
    println(Derived("t").make({ it.uppercase() })("abc"))
}
