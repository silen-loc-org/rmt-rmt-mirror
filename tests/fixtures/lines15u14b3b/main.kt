class Person(first: String, last: String) { val full = "$first $last"; val initials: String; init { initials = "${first[0]}${last[0]}" } }
class P(val name: String) { var age = 0; init { age = name.length }; constructor(n: String, a: Int) : this(n) { age = a } }
fun main() { val p = Person("Ada", "Lovelace"); println(p.full); println(p.initials); println(P("abc").age); println(P("x", 9).age) }
