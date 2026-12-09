fun main() { val s = "a,b,,c"; println(s.split(",").filter { it.isNotEmpty() }.size) }
