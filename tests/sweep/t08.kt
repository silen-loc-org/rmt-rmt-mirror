fun main() { val r = Regex("[0-9]+"); println(r.findAll("a12b345").map { it.value }.toList()); println("x1y2".replace(Regex("[0-9]"), "#")); println(r.matches("123")) }
