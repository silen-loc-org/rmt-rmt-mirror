class Person(first: String, last: String) { val full = "$first $last"; val initials: String; init { initials = "${first[0]}${last[0]}" } }
fun main() { val p = Person("Ada", "Lovelace"); println(p.full); println(p.initials) }
